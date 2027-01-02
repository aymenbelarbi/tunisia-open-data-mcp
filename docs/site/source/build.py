#!/usr/bin/env python3
"""Write the website's pages into docs/site/pages from content.py, sources.toml and slides.json.

    python3 docs/site/source/build.py            write the pages
    python3 docs/site/source/build.py --check    fail if a page differs from what would be written
    python3 docs/site/source/build.py --preview DIR   also lay the site out as GitHub Pages serves it
    python3 docs/site/source/build.py --sources FILE --preview DIR   a preview from another list of sources

What the programs themselves know of a source is read from their own files: the catalogue
crates/tn-geo/data/sources.toml, the register of terms and the recorded list of tools. So a page
cannot say something else, and the build stops when a source has no words or its terms no translation.

GitHub Pages builds the branch with Jekyll: each page carries its address in `permalink`, and
_config.yml keeps the rest of the repository out of the site. Standard library only.
"""

import hashlib
import html
import json
import re
import shutil
import struct
import sys
import tomllib
from pathlib import Path
from urllib.parse import urlsplit

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).parent))
import content as C  # noqa: E402

SITE = Path(__file__).resolve().parents[1]
ROOT = SITE.parents[1]
ORIGIN = "https://aymenbelarbi.github.io"
BASE = "/tunisia-open-data-mcp"
FILES = BASE + "/docs/site"
LANGS = ("en", "fr", "ar")
PAGES = ("home", "why", "sources", "examples", "install")
SLUG = {"home": "", "why": "why/", "sources": "sources/", "examples": "examples/", "install": "install/"}
MOVED = {"research/": "#papers", "presentation/": "#slides"}  # earlier addresses, now parts of the examples page
VERSION = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text(encoding="utf-8"), re.M).group(1)
RELEASED = re.search(rf"^## v?{re.escape(VERSION)}\b[^\n]*?(\d{{4}}-\d\d-\d\d)", (ROOT / "CHANGELOG.md").read_text(encoding="utf-8"), re.M).group(1)
SLIDES = json.loads((Path(__file__).parent / "slides.json").read_text(encoding="utf-8"))
ICONS = {p.stem: re.sub(r"<svg [^>]*>", '<svg viewBox="0 0 256 256" fill="currentColor" aria-hidden="true">', p.read_text(encoding="utf-8")).strip() for p in (SITE / "icons").glob("*.svg")}
MONTHS = {"en": "January February March April May June July August September October November December".split(),
          "fr": "janvier février mars avril mai juin juillet août septembre octobre novembre décembre".split(),
          "ar": "جانفي فيفري مارس أفريل ماي جوان جويلية أوت سبتمبر أكتوبر نوفمبر ديسمبر".split()}


def option(name):
    return Path(sys.argv[sys.argv.index(name) + 1]) if name in sys.argv else None


def toml(path):
    return tomllib.loads(path.read_text(encoding="utf-8"))


CATALOGUE = {x["id"]: x for x in toml(ROOT / "crates/tn-geo/data/sources.toml")["source"]}
REGISTER = {x["id"]: x for x in json.loads((ROOT / "crates/tn-mcp-common/data/reuse-conditions.json").read_text(encoding="utf-8"))["entries"]}


def stated_terms(p, entries):
    """The terms of a source, in the words of the catalogue or of the register."""
    known = REGISTER[p["register"]] if "register" in p else None
    if known is None:
        return entries[0]["terms"]
    if known["licence_scope"] == "per_record":
        said = "stated by each dataset"
    else:
        said = known["licence_title"] or ("none stated" if known["stated_terms"] == "not established" else None)
    if (said is None) != ("terms" in p):
        raise SystemExit(f"{p['key']}: write `terms` when the register quotes terms without a title, and only then")
    return said or p["terms"]


def load_sources(path):
    """Every source of sources.toml, with what the catalogue and the register say of it."""
    found, used = [], set()
    for p in toml(path)["source"]:
        entries = [CATALOGUE[i] for i in p.get("catalogue", [])]
        if used & set(p.get("catalogue", [])) or any(p["authority"] != e["authority"] for e in entries):
            raise SystemExit(f"{p['key']}: a catalogue entry is named twice or belongs to the other authority")
        used |= set(p.get("catalogue", []))
        if "theme" in p:
            (e,) = entries
            p |= dict(title=e["title"], publisher=e["publisher"], cite=e["cite"], url=e["address"], host=urlsplit(e["address"]).netloc, read=e["read"] != "link", prog="tn-geo-mcp", checked=e["verified"])
        p.setdefault("read", True)
        p["checked"] = str(p["checked"])
        known = REGISTER.get(p.get("register"), {})
        if known.get("licence_scope") == "source" and known["licence_title"] and "cite" not in p:
            raise SystemExit(f"{p['key']}: one licence covers the whole source, so write the credit it asks for in `cite`")
        p["terms"] = C.TERMS[stated_terms(p, entries)]
        home = p.get("theme") in dict(C.THEMES) if "theme" in p else p["family"] in [f["key"] for f in C.FAMILIES]
        words = [p[k] for k in ("name", "about", "what", "n", "d", "why") if k in p]
        if not home or "what" not in p or any(set(w) != set(LANGS) for w in words):
            raise SystemExit(f"{p['key']}: its section is unknown, or words are missing in a language")
        found.append(p)
    if used != set(CATALOGUE) or len({p["key"] for p in found}) != len(found):
        raise SystemExit(f"not on the page: {sorted(set(CATALOGUE) - used)}, or a key is used twice")
    return found


SOURCES = load_sources(option("--sources") or Path(__file__).parent / "sources.toml")
NATIONAL = [p for p in SOURCES if p["authority"] == "national"]
EXTERNAL = [p for p in SOURCES if p["authority"] == "external"]
# The programs that serve one portal with the tools of another program are left out of the count.
ONE_PORTAL = {"tn-datagovtn-mcp", "tn-agridata-mcp", "tn-transport-mcp", "tn-openculture-mcp"}
TOOLS = [s.split()[0] for s in (ROOT / "tests/conformance/golden/tool-surface.txt").read_text(encoding="utf-8").splitlines() if s and not s.startswith("#") and s.split()[0] not in ONE_PORTAL]
COUNTS = {
    "national": len(NATIONAL), "external": len(EXTERNAL), "tools": len(TOOLS),
    "read": sum(p["read"] for p in SOURCES), "ext_read": sum(p["read"] for p in EXTERNAL), "ext_named": sum(not p["read"] for p in EXTERNAL),
    **{f["key"]: sum(p.get("family") == f["key"] for p in SOURCES) for f in C.FAMILIES},
}


def counted(key, lang):
    n, forms = COUNTS[key], C.COUNTED[key][lang]
    if lang == "ar":
        form = forms[0 if 3 <= n % 100 <= 10 else 1 if n % 100 >= 11 else 2]
    else:
        form = forms[0 if n == 1 else 1]
    return form.format(n=n)


def filled(x, lang=None):
    """The words of content.py with each @name@ replaced by what was counted."""
    if isinstance(x, dict):
        return {k: filled(v, k if k in LANGS else lang) for k, v in x.items()}
    if isinstance(x, (list, tuple)):
        return type(x)(filled(v, lang) for v in x)
    if isinstance(x, str):
        return re.sub(r"@(n\.)?([a-z_]+)@", lambda k: str(COUNTS[k[2]]) if k[1] else counted(k[2], lang), x)
    return x


QUOTED = {x["key"]: x for x in json.loads((Path(__file__).parent / "places.json").read_text(encoding="utf-8"))}


def quoted(key, lang):
    """The words of one recorded answer, with the values that places.json quotes from it."""
    def value(k):
        v = QUOTED[key]["quoted"][k[1]]["is"]
        if isinstance(v, str):
            return v
        s = num(round(v, int(k[2])) if k[2] else v, lang).replace("-", "\u2212")
        return f"[[{s}]]" if lang == "ar" and v < 0 else s
    put = lambda s: re.sub(r"<([a-z0-9_]+)(?::(\d))?>", value, s)  # noqa: E731
    return {k: [put(s) for s in v[lang]] if isinstance(v[lang], list) else put(v[lang]) for k, v in C.PLACES[key].items()}


for _name in ("META", "HOME", "FAMILIES", "SRC", "EXAMPLES", "INSTALL", "WHY"):
    setattr(C, _name, filled(getattr(C, _name)))


def url(page, lang):
    return f"{BASE}/{'' if lang == 'en' else lang + '/'}{SLUG[page]}"


def stamp(name):
    return f"{FILES}/{name}?v={hashlib.sha256((SITE / name).read_bytes()).hexdigest()[:8]}"


def png_size(name):
    return struct.unpack(">II", (SITE / name).read_bytes()[16:24])


def day(iso, lang):
    y, m, d = (int(v) for v in iso.split("-"))
    return typo(f"{'1er' if lang == 'fr' and d == 1 else d} {MONTHS[lang][m - 1]} {y}", lang)


def typo(s, lang):
    """The spaces and quotes each language asks for."""
    if lang == "fr":
        s = s.replace("'", "’")
        s = re.sub(r" ([;!?%»])", "\u202f\\1", s).replace("« ", "«\u202f").replace(" :", "\u00a0:")
        s = re.sub(r"(?<=\d) (?=\d{3}\b)", "\u202f", s)
        s = re.sub(r"(\d) (milliards?|millions?|km|octobre|décembre|août|février|janvier)\b", "\\1\u00a0\\2", s)
    elif lang == "en":
        s = re.sub(r"(\d) (billion|million|km|October|December|August|January)\b", "\\1\u00a0\\2", s)
    else:
        s = re.sub(r"(?<=\d) (?=\d{3}\b)", "\u00a0", s)
        s = re.sub(r"[+−]?\d[\d,]*%", "\u200e\\g<0>\u200f", s)
        s = re.sub(r"(\d) (مليار|مليون|كم|أكتوبر|ديسمبر|أوت|جانفي)", "\\1\u00a0\\2", s)
    return s


def m(s, lang):
    """Text with the inline marks of content.py turned into HTML."""
    out = []
    for part in re.split(r"(`[^`]+`|\[\[.+?\]\]|\{[^|{}]+\|[^{}]+\}|\*\*.+?\*\*)", s):
        if part.startswith("`"):
            out.append(f'<code dir="ltr">{html.escape(part[1:-1])}</code>')
        elif part.startswith("[["):
            out.append(f'<bdi dir="ltr">{html.escape(part[2:-2])}</bdi>')
        elif part.startswith("{"):
            href, text = part[1:-1].split("|", 1)
            out.append(f'<a href="{html.escape(href)}">{m(text, lang)}</a>')
        elif part.startswith("**"):
            out.append(f"<strong>{m(part[2:-2], lang)}</strong>")
        else:
            text = html.escape(typo(part, lang), quote=False)
            out.append(re.sub(r"\w+-(?:ils?|elles?|t-il|vous|moi)\b", r'<span class="nb">\g<0></span>', text) if lang == "fr" else text)
    return "".join(out)


def num(v, lang):
    s = f"{v:g}"
    return s if lang == "en" else s.replace(".", ",")


def lines(parts, lang):
    return "".join(f'<span class="ln" style="--i:{i}"><span>{m(p, lang)}</span></span> ' for i, p in enumerate(parts)).strip()


def star(lang, cls="btn ghost", key="star"):
    return f'<a class="{cls}" href="{C.REPO}" aria-label="{html.escape(typo(C.UI["star_long"][lang], lang))}">{ICONS["star"]}<span>{m(C.UI[key][lang], lang)}</span></a>'


def pdf(href, text, lang, cls="btn ghost", hreflang=None):
    return (f'<a class="{cls}" href="{FILES}/files/{href}" target="_blank" rel="noopener" type="application/pdf" hreflang="{hreflang or lang}">'
            f'<span>{text}</span>{ICONS["arrow-up-right"]}<span class="vh"> ({m(C.UI["new_tab"][lang], lang)})</span></a>')


def lang_links(page, lang, cls):
    items = []
    for l in LANGS:
        cur = ' aria-current="true"' if l == lang else ""
        short = {"en": "EN", "fr": "FR", "ar": "ع"}[l]
        items.append(f'<li><a href="{url(page, l)}" lang="{l}" hreflang="{l}" aria-label="{C.UI["lang_name"][l]}"{cur}><span class="long">{C.UI["lang_name"][l]}</span><span class="short" aria-hidden="true">{short}</span></a></li>')
    return f'<ul class="{cls}" aria-label="{m(C.UI["languages"][lang], lang)}">{"".join(items)}</ul>'


def motion(lang, cls=""):
    a, b = (html.escape(typo(C.UI[k][lang], lang)) for k in ("pause", "play"))
    return f'<button type="button" class="motion {cls}" data-pause="{a}" data-play-label="{b}" aria-label="{a}" title="{a}"><i></i><span>{a}</span></button>'


def header(page, lang):
    links = "".join(f'<li><a href="{url(p, lang)}"{" aria-current=page" if p == page else ""}>{m(C.UI[p][lang], lang)}</a></li>' for p in ("why", "sources", "examples", "install"))
    return f"""<a class="skip" href="#main">{m(C.UI["skip"][lang], lang)}</a>
<header class="top"><div class="bar">
<a class="brand" href="{url("home", lang)}" dir="ltr"><i class="dot"></i><span>{C.UI["name"][lang]}</span></a>
<nav class="wide" aria-label="{m(C.UI["main_nav"][lang], lang)}"><ul>{links}</ul></nav>
{lang_links(page, lang, "langs")}
{motion(lang, "icon")}
{star(lang, "btn small star")}
<details class="menu"><summary aria-label="{m(C.UI["menu"][lang], lang)}">{ICONS["list"]}{ICONS["x"]}</summary>
<div class="sheet"><nav aria-label="{m(C.UI["menu"][lang], lang)}"><ul>{links}</ul></nav>{motion(lang)}{star(lang)}</div></details>
</div></header>"""


def footer(page, lang):
    f = C.FOOT
    return f"""<footer class="foot"><div class="wrap">
<p>{m(f["note"][lang], lang)}</p>
<ul class="links"><li><a href="{C.REPO}">{m(f["code"][lang], lang)}</a></li><li><a href="{C.DOC}docs/04-ops-reference/USER-GUIDE.md">{m(f["guide"][lang], lang)}</a></li><li><a href="{C.REPO}/issues">{m(f["issue"][lang], lang)}</a></li></ul>
{lang_links(page, lang, "langs")}
</div></footer>"""


def person():
    return {"@type": "Person", "@id": ORIGIN + BASE + "/#author", "name": "Aymen Belarbi", "alternateName": "أيمن بالعربي", "url": "https://github.com/aymenbelarbi"}


def ld_paper(p, lang):
    f = f"{ORIGIN}{FILES}/files/{p['file']}-paper-{lang}.pdf"
    return {"@type": "ScholarlyArticle", "@id": f"{ORIGIN}{url('examples', lang)}#{p['key']}", "headline": p["title"][lang], "abstract": p["find"][lang], "inLanguage": lang,
            "datePublished": "2026-12-26", "author": {"@id": ORIGIN + BASE + "/#author"}, "creativeWorkStatus": "Working paper, not peer reviewed",
            "url": f"{ORIGIN}{url('examples', lang)}#{p['key']}", "encoding": {"@type": "MediaObject", "contentUrl": f, "encodingFormat": "application/pdf"}}


def crumbs(page, lang):
    return {"@type": "BreadcrumbList", "itemListElement": [
        {"@type": "ListItem", "position": 1, "name": C.UI["home"][lang], "item": ORIGIN + url("home", lang)},
        {"@type": "ListItem", "position": 2, "name": C.UI[page][lang], "item": ORIGIN + url(page, lang)}]}


def graph(page, lang):
    here = ORIGIN + url(page, lang)
    g = [person()]
    if page == "home":
        g.append({"@type": "WebSite", "@id": ORIGIN + BASE + "/#site", "name": "Tunisia Open Data MCP", "url": ORIGIN + BASE + "/", "inLanguage": list(LANGS), "publisher": {"@id": ORIGIN + BASE + "/#author"}})
        g.append({"@type": "SoftwareSourceCode", "@id": ORIGIN + BASE + "/#software", "name": "Tunisia Open Data MCP", "description": C.META["home"]["desc"][lang], "codeRepository": C.REPO,
                  "programmingLanguage": "Rust", "version": VERSION, "license": "https://www.apache.org/licenses/LICENSE-2.0", "author": {"@id": ORIGIN + BASE + "/#author"}, "url": here})
    if page == "install":
        g.append({"@type": "TechArticle", "headline": C.META[page]["title"][lang], "description": C.META[page]["desc"][lang], "inLanguage": lang, "author": {"@id": ORIGIN + BASE + "/#author"}, "url": here})
    if page == "why":
        g.append({"@type": "Article", "headline": C.META[page]["title"][lang], "description": C.META[page]["desc"][lang], "inLanguage": lang, "datePublished": "2026-12-27", "author": {"@id": ORIGIN + BASE + "/#author"}, "url": here})
    if page == "sources":
        g.append({"@type": "CollectionPage", "name": C.META[page]["title"][lang], "description": C.META[page]["desc"][lang], "inLanguage": lang, "url": here, "mainEntity": {"@type": "ItemList", "numberOfItems": len(SOURCES), "itemListElement": [
            {"@type": "ListItem", "position": i, "name": p["name"][lang] if "name" in p else p["title"], "url": f"{here}#{p['key']}"} for i, p in enumerate(NATIONAL + EXTERNAL, 1)]}})
    if page == "examples":
        g.append({"@type": "CollectionPage", "name": C.META[page]["title"][lang], "inLanguage": lang, "url": here, "hasPart": [{"@id": f"{here}#{p['key']}"} for p in C.PAPERS] + [{"@id": here + "#slides"}]})
        g += [ld_paper(p, lang) for p in C.PAPERS]
        g.append({"@type": "PresentationDigitalDocument", "@id": here + "#slides", "name": C.DECK["h1"][lang], "description": C.DECK["sub"][lang], "inLanguage": lang, "datePublished": "2026-12-27", "author": {"@id": ORIGIN + BASE + "/#author"}, "url": here + "#slides",
                  "encoding": {"@type": "MediaObject", "contentUrl": f"{ORIGIN}{FILES}/files/presentation-{lang}.pdf", "encodingFormat": "application/pdf"}})
    if page != "home":
        g.append(crumbs(page, lang))
    return json.dumps({"@context": "https://schema.org", "@graph": g}, ensure_ascii=False, separators=(",", ":")).replace("{{", "{ {").replace("}}", "} }").replace("</", "<\\/")


def head(page, lang):
    t, d = typo(C.META[page]["title"][lang], lang), typo(C.META[page]["desc"][lang], lang)
    e = html.escape
    alts = "".join(f'<link rel="alternate" hreflang="{l}" href="{ORIGIN}{url(page, l)}">\n' for l in LANGS) + f'<link rel="alternate" hreflang="x-default" href="{ORIGIN}{url(page, "en")}">'
    fonts = [("fonts/geist-latin-wght-normal.woff2")] + (["fonts/plex-arabic-600.woff2", "fonts/plex-arabic-400.woff2"] if lang == "ar" else [])
    pre = "\n".join(f'<link rel="preload" as="font" type="font/woff2" href="{FILES}/{f}" crossorigin>' for f in fonts)
    img = f"{ORIGIN}{FILES}/share/{lang}.png"
    return f"""<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<title>{e(t)}</title>
<meta name="description" content="{e(d)}">
<meta name="robots" content="max-image-preview:large">
<meta name="author" content="Aymen Belarbi">
<meta name="theme-color" content="#0A0B0D">
<meta name="color-scheme" content="dark">
<link rel="canonical" href="{ORIGIN}{url(page, lang)}">
{alts}
<link rel="icon" type="image/svg+xml" href="{FILES}/icon.svg">
<link rel="apple-touch-icon" href="{FILES}/share/touch.png">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Tunisia Open Data MCP">
<meta property="og:locale" content="{dict(en="en_US", fr="fr_FR", ar="ar_TN")[lang]}">
<meta property="og:title" content="{e(t)}">
<meta property="og:description" content="{e(d)}">
<meta property="og:url" content="{ORIGIN}{url(page, lang)}">
<meta property="og:image" content="{img}">
<meta property="og:image:alt" content="{e(typo(C.HOME["map_alt"][lang], lang))}">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
{pre}
<link rel="stylesheet" href="{stamp("site.css")}">
<script>document.documentElement.classList.add("js")</script>
<script type="application/ld+json">{graph(page, lang)}</script>"""


def bars(lang):
    top = max(v for _, v in C.EXPORTS)
    li = "".join(f'<li style="--v:{v / top:.4f}"><b>{num(v, lang)}</b><i></i><span>{y}</span></li>' for y, v in C.EXPORTS)
    return f'<ol class="bars" data-bars>{li}</ol>'


def logo(p, lang):
    if "logo" not in p:
        return f'<span class="logo mark" aria-hidden="true">{html.escape(p["mark"])}</span>'
    name = p["logo"] + ("-ar" if p["logo"] in ("transport", "finance") and lang == "ar" else "")
    w, h = png_size(f"logos/{name}.png")
    return f'<span class="logo{" light" if p["light"] else ""}"><img src="{FILES}/logos/{name}.png" width="{w}" height="{h}" alt="{html.escape(typo(C.LOGO_ALT[p["logo"]][lang], lang))}" loading="lazy" decoding="async"></span>'


def standing(p, lang):
    """Who reads a source, under which terms it is published, and when it was last checked."""
    t = lambda k: m(C.SRC[k][lang], lang)  # noqa: E731
    by = f'{t("reads")} <code dir="ltr">{p["prog"]}</code>' if p["read"] else f'<b>{t("address")}</b>'
    cite = p.get("cite")
    credit = "" if cite is None else f'<p class="by">{t("cite")} {m(cite[lang], lang) if isinstance(cite, dict) else f"""<bdi dir="ltr">{html.escape(cite)}</bdi>"""}</p>'
    return f'<p class="by">{by}</p><p class="by">{t("terms")} {m(p["terms"][lang], lang)}. {t("seen")} <time datetime="{p["checked"]}">{day(p["checked"], lang)}</time></p>{credit}'


def source_row(p, lang):
    """A source with a section of its own: its logo, what it holds and how large that is."""
    count = f'<p class="num">{m(p["n"][lang], lang)} <small>{m(p["d"][lang], lang)}</small></p>' if "n" in p and "d" in p else f'<p class="num">{m(p["n"][lang], lang)}</p>' if "n" in p else ""
    note = f'. {m(p["why"][lang], lang)}' if "why" in p else ""
    new = f' <span class="new">{m(C.SRC["new"][lang], lang)}</span>' if p.get("new") else ""
    return f"""<li class="portal src" id="{p["key"]}">{logo(p, lang)}<div class="what"><h3>{m(p["name"][lang], lang)}{new}</h3><a href="{p["url"]}" dir="ltr">{p["host"]}</a><p>{m(p["what"][lang], lang)}</p>
{count}<p class="reach {p["reach"]}"><i></i><span>{m(C.REACH[p["reach"]][lang], lang)}{note}</span></p>{standing(p, lang)}</div></li>"""


def source_card(p, lang):
    """A source on a place: its own title and publisher, and what it tells."""
    e = html.escape
    return f"""<li id="{p["key"]}"><h4><a href="{e(p["url"])}"><bdi lang="en" dir="ltr">{e(p["title"])}</bdi></a></h4><p>{m(p["what"][lang], lang)}</p><p class="by"><bdi lang="en" dir="ltr">{e(p["publisher"])}</bdi></p>{standing(p, lang)}</li>"""


def sources(lang):
    """Every source once: the Tunisian ones, then the international ones, then the same by subject."""
    x = C.SRC
    t = lambda k: m(x[k][lang], lang)  # noqa: E731
    chip = lambda to, n, name: f'<a href="#{to}"><b>{n}</b>{name}</a>'  # noqa: E731
    own = {f["key"]: [p for p in SOURCES if p.get("family") == f["key"]] for f in C.FAMILIES}
    fam = {f["key"]: f for f in C.FAMILIES}
    of = lambda k: chip(k, COUNTS[k], m(fam[k]["name"][lang], lang))  # noqa: E731
    tree = f"""<div class="tree" role="group" aria-label="{t("tree")}"><p>{t("tree")}</p><ul>
<li><span>{t("tn")}</span><ul><li>{of("portals")}</li><li>{of("bodies")}</li></ul></li><li>{of("citizens")}</li><li>{chip("international", COUNTS["external"], t("world"))}</li></ul></div>"""
    part = {}
    for f in C.FAMILIES:
        part[f["key"]] = f"""<section class="split tall family" id="{f["key"]}"><div class="wrap"><div class="words"><p class="kick">{m(f["kind"][lang], lang)}</p><h2>{m(f["name"][lang], lang)}</h2><p class="body">{m(f["p"][lang], lang)}</p>
<div class="stage" data-scene="{f["scene"]}" aria-hidden="true"></div><p class="note">{m(f["see"][lang], lang)}</p></div><ul class="portals">{"".join(source_row(p, lang) for p in own[f["key"]])}</ul></div></section>"""
    themes = []
    for key, name in C.THEMES:
        cards = [p for p in EXTERNAL if p.get("theme") == key]
        themes.append(f'<h3 class="sm" id="{key}">{m(name[lang], lang)} <small>{len(cards)}</small></h3><ul class="cards">{"".join(source_card(p, lang) for p in cards)}</ul>')
    jump = "".join(f'<li><a href="#{k}">{m(n[lang], lang)}</a></li>' for k, n in C.THEMES)
    name, theme = {p["key"]: p for p in SOURCES}, dict(C.THEMES)
    cols = [m(f.get("column", f["name"])[lang], lang) for f in C.FAMILIES]
    body = []
    for subject, keys in C.SUBJECTS:
        cells = []
        for f, col in zip(C.FAMILIES, cols):
            links = [f'<a href="#{k}" dir="ltr">{name[k].get("mark", name[k]["host"])}</a>' for k in keys if k in name and name[k].get("family") == f["key"]]
            links += [f'<a class="to" href="#{k}">{m(theme[k][lang], lang)}</a>' for k in keys if k in theme and f["key"] == "world"]
            cells.append(f'<td data-in="{col}">{"".join(links)}</td>' if links else f'<td class="no"><span class="vh">{t("none")}</span></td>')
        body.append(f'<tr><th scope="row">{m(subject[lang], lang)}</th>{"".join(cells)}</tr>')
    gaps = "".join(f'<tr><th scope="row"><bdi dir="ltr">{h}</bdi></th><td>{m(w[lang], lang)}</td><td>{m(y[lang], lang)}</td></tr>' for h, w, y in x["gaps"])
    gap_c = "".join(f'<th scope="col">{m(v, lang)}</th>' for v in x["gap_c"][lang])
    counts = ",".join(str(COUNTS["external"] if f["key"] == "world" else COUNTS[f["key"]]) for f in C.FAMILIES)
    return f"""<section class="hero sub"><div class="wrap"><div class="words"><h1>{lines(x["h1"][lang], lang)}</h1><p class="lead">{t("sub")}</p>{tree}</div>
<div class="stage" data-scene="atlas" data-focus="0" data-count="{counts}" aria-hidden="true"></div></div></section>
{part["portals"]}
{part["bodies"]}
{part["citizens"]}
<section class="doc wide" id="international"><div class="wrap"><h2>{t("ext_h")}</h2><p class="body">{t("ext_p")}</p><p class="body">{t("ext_p2")}</p></div></section>
{part["world"]}
<section class="doc wide" id="places"><div class="wrap"><h2>{t("place_h")}</h2><p class="body">{t("place_p")}</p><ul class="jump">{jump}</ul>{"".join(themes)}</div></section>
<section class="doc wide" id="subjects"><div class="wrap"><h2>{t("by_h")}</h2><p class="body">{t("by_p")}</p>
<table class="grid" data-play><thead><tr><th scope="col">{t("subject")}</th>{"".join(f'<th scope="col">{c}</th>' for c in cols)}</tr></thead><tbody>{"".join(body)}</tbody></table></div></section>
<section class="doc wide"><div class="wrap"><h2>{t("gap_h")}</h2><div class="scroll" tabindex="0" role="region" aria-label="{t("gap_h")}"><table><thead><tr>{gap_c}</tr></thead><tbody>{gaps}</tbody></table></div><p class="note">{t("checked")}</p></div></section>
<section class="end"><div class="wrap"><div class="stage" data-scene="orbit" aria-hidden="true"></div>
<h2>{t("end_h")}</h2><p class="body">{t("end_p")}</p><div class="acts"><a class="btn red" href="{C.REPO}/issues/new/choose">{t("suggest")}</a>{star(lang)}</div></div></section>"""


def answer(key, lang):
    """A recorded answer about a place: the question, the call, what came back and what is missing."""
    x, call = quoted(key, lang), QUOTED[key]
    args = ", ".join(f"{k}: {json.dumps(v)}" for k, v in call["arguments"].items())
    return f"""<div class="chat" data-play><p class="q"><span>{m(x["q"], lang)}</span></p>
<p class="call" dir="ltr">{ICONS["check"]}<code>{call["tool"]}</code><span>{html.escape(args)}</span></p>
<div class="ans"><h3>{m(x["h"], lang)}</h3><ul>{"".join(f"<li>{m(s, lang)}</li>" for s in x["says"])}</ul><p class="src">{m(x["src"], lang)}</p><p class="src warn">{m(x["gap"], lang)}</p></div></div>"""


def home(lang):
    h = C.HOME
    t = lambda k: m(h[k][lang], lang)  # noqa: E731
    facts = "".join(f"<li>{m(x, lang)}</li>" for x in h["facts"][lang])
    places = "".join(f'<li><bdi dir="ltr" lang="fr">{x}</bdi></li>' for x in C.MUSEUMS)
    to, arrow = url("sources", lang), ICONS["arrow-right"]
    added = "".join(f'<li class="add"><i class="mk"></i><a href="{to}#{p["key"]}"><span><b>{m(p["name"][lang], lang)}</b>{m(p["about"][lang], lang)}</span>{arrow}</a></li>' for p in NATIONAL)
    added += f'<li class="add more"><i class="mk"></i><a href="{to}#international"><span><b><span class="plus" dir="ltr">+{COUNTS["external"]}</span> {t("more")}</b>{t("more_p")}</span>{arrow}</a></li>'
    papers = "".join(f'<li><a href="{url("examples", lang)}#{p["key"]}"><span class="kick">{m(p["topic"][lang], lang)}</span><b>{m(p["ask"][lang], lang)}</b>{ICONS["arrow-right"]}</a></li>' for p in C.PAPERS)
    trust = "".join(f"<li><h3>{m(a, lang)}</h3><p>{m(b, lang)}</p></li>" for a, b in h["trust"][lang])
    start = "".join(f"<li><h3>{m(a, lang)}</h3><p>{m(b, lang)}</p></li>" for a, b in h["start"][lang])
    return f"""<section class="hero"><div class="wrap">
<div class="words"><h1>{lines(h["h1"][lang], lang)}</h1>
<p class="lead">{t("sub")}</p>
<div class="acts"><a class="btn red" href="{url("install", lang)}">{t("cta")}</a>{star(lang)}</div>
<ul class="facts">{facts}</ul></div>
<div class="stage" data-scene="map" role="img" aria-label="{html.escape(h["map_alt"][lang])}"></div>
</div></section>

<section class="split story" id="why"><div class="wrap">
<div class="words"><h2>{t("why_h")}</h2><p class="body">{t("why_p")}</p><p class="body">{t("why_p2")}</p>
<div class="acts"><a class="btn ghost" href="{url("why", lang)}">{t("why_cta")}</a></div></div>
<div class="stage" data-scene="file" aria-hidden="true"></div>
</div></section>

<section class="split flip" id="ask"><div class="wrap">
<div class="stage" data-scene="places" aria-hidden="true"></div>
<div class="words"><h2>{t("ask_h")}</h2><p class="body">{t("ask_p")}</p>
<div class="chat" data-play><p class="q"><span>{t("ask_q")}</span></p>
<p class="call" dir="ltr">{ICONS["check"]}<code>find_cultural_sites</code><span>query: "musee"</span></p>
<div class="ans"><h3>{t("ask_n")}</h3><ul>{places}</ul><p class="more">{t("ask_more")}</p><p class="src">{t("ask_src")}</p><p class="src warn">{t("ask_cav")}</p></div></div>
<p class="note">{t("ask_cap")}</p></div>
</div></section>

<section class="split" id="place"><div class="wrap">
<div class="words"><h2>{t("geo_h")}</h2><p class="body">{t("geo_p")}</p>{answer("shore", lang)}<p class="note">{t("geo_not")}</p>
<div class="acts"><a class="btn ghost" href="{url("examples", lang)}#place">{t("geo_cta")}</a></div></div>
<div class="stage" data-scene="sea" aria-hidden="true"></div>
</div></section>

<section class="split tall" id="portals"><div class="wrap">
<div class="words"><h2>{t("portals_h")}</h2><p class="body">{t("portals_p")}</p>
<div class="stage" data-scene="hub" aria-hidden="true"></div></div>
<div class="list"><ul class="added">{added}</ul><div class="acts"><a class="btn ghost" href="{url("sources", lang)}">{t("portals_cta")}</a></div></div>
</div></section>

<section class="split flip" id="rows"><div class="wrap">
<figure class="chart"><p class="q still"><span>{t("rows_q")}</span></p><div class="stage" data-scene="bars">{bars(lang)}</div><figcaption><b>{t("rows_t")}</b>{t("rows_cap")}</figcaption></figure>
<div class="words"><h2>{t("rows_h")}</h2><p class="body">{t("rows_p")}</p>
</div>
</div></section>

<section class="papers" id="examples"><div class="stage sea" data-scene="sea" aria-hidden="true"></div><div class="wrap">
<div class="words"><h2>{t("res_h")}</h2><p class="body">{t("res_p")}</p>
<div class="acts"><a class="btn ghost" href="{url("examples", lang)}">{t("res_all")}</a></div></div>
<ol class="plist">{papers}</ol>
<a class="cover" href="{url("examples", lang)}#slides"><img src="{FILES}/slides/{lang}/01.webp" width="1600" height="900" loading="lazy" decoding="async" alt="{html.escape(typo(C.DECK["h1"][lang], lang))}"></a>
</div></section>

<section class="trust"><div class="wrap"><h2>{t("trust_h")}</h2><ul class="six">{trust}</ul></div></section>

<section class="start"><div class="wrap"><h2>{t("start_h")}</h2><ol class="steps">{start}</ol><div class="acts"><a class="btn ghost" href="{url("install", lang)}">{t("start_cta")}</a></div></div></section>

<section class="end"><div class="wrap"><div class="stage" data-scene="orbit" aria-hidden="true"></div>
<h2>{t("end_h")}</h2><p class="body">{t("end_p")}</p><div class="acts">{star(lang, "btn red", "star_long")}</div>
<p class="ver"><span dir="ltr">v{VERSION}</span> <time datetime="{RELEASED}">{day(RELEASED, lang)}</time></p></div></section>"""


def code(text, lang, name):
    return f'<div class="code" dir="ltr"><pre tabindex="0" aria-label="{html.escape(name)}"><code>{html.escape(text)}</code></pre><button type="button" class="copy" data-copy data-done="{html.escape(C.UI["copied"][lang])}" lang="{lang}">{ICONS["copy"]}<span>{m(C.UI["copy"][lang], lang)}</span></button></div>'


def install(lang):
    i = C.INSTALL
    t = lambda k: m(i[k][lang], lang)  # noqa: E731
    build = f"git clone {C.REPO}.git\ncd tunisia-open-data-mcp\ncargo build --release --bin tn-opendata-mcp\nsudo install -m 755 target/release/tn-opendata-mcp /usr/local/bin/"
    conf = '{\n  "mcpServers": {\n    "tn-opendata": {\n      "command": "/usr/local/bin/tn-opendata-mcp"\n    }\n  }\n}'
    cli = "claude mcp add --transport stdio --scope user tn-opendata -- /usr/local/bin/tn-opendata-mcp"
    one_more = lambda b: f"cargo build --release --bin {b}\nsudo install -m 755 target/release/{b} /usr/local/bin/\nclaude mcp add --transport stdio --scope user {b.removesuffix('-mcp')} -- /usr/local/bin/{b}"  # noqa: E731
    where = "".join(f"<div><dt>{m(a, lang)}</dt><dd>{m(b, lang)}</dd></div>" for a, b in i["s2_t"][lang])
    prog = "".join(f'<tr><th scope="row"><code dir="ltr">{a}</code></th><td>{m(c[lang], lang)}</td><td class="n">{TOOLS.count(a)}</td></tr>' for a, c in i["prog"])
    th = "".join(f'<th scope="col">{m(x, lang)}</th>' for x in i["prog_c"][lang])
    tools = "".join(f'<div><dt><code dir="ltr">{a}</code></dt><dd>{m(b[lang], lang)}</dd></div>' for a, b in i["tools"])
    fix = "".join(f"<details><summary><span>{m(a, lang)}</span></summary><p>{m(b, lang)}</p></details>" for a, b in i["fix"][lang])
    hosting = f"{C.DOC}docs/04-ops-reference/hosting/"
    host_th = "".join(f'<th scope="col">{m(x, lang)}</th>' for x in i["host_c"][lang])
    host = "".join(f'<tr><th scope="row"><a href="{hosting}{a}.md">{m(b[lang], lang)}</a></th><td>{m(c[lang], lang)}</td><td>{m(d[lang], lang)}</td></tr>' for a, b, c, d in i["host"])
    more = "".join(f'<li><a href="{C.DOC}{b}">{m(a, lang)}{ICONS["arrow-right"]}</a></li>' for a, b in i["more"][lang])
    return f"""<section class="hero sub"><div class="wrap"><div class="words"><h1>{lines(i["h1"][lang], lang)}</h1><p class="lead">{t("sub")}</p></div>
<div class="stage" data-scene="glyph" data-glyph="&gt;_" aria-hidden="true"></div></div></section>
<section class="doc"><div class="wrap"><ol class="big">
<li><h2>{t("s1_h")}</h2><p class="body">{t("s1_p")}</p>{code(build, lang, i["s1_h"][lang])}<p class="note">{t("s1_w")}</p><p class="note">{t("s1_r")}</p></li>
<li><h2>{t("s2_h")}</h2><p class="body">{t("s2_p")}</p>{code(conf, lang, i["s2_h"][lang])}<h3 class="sm">{t("s2_where")}</h3><dl class="kv">{where}</dl>{code(cli, lang, "Claude Code")}</li>
<li><h2>{t("s3_h")}</h2><p class="q still"><span>{t("s3_q")}</span></p><p class="body">{t("s3_p")}</p></li></ol></div></section>
<section class="doc"><div class="wrap"><h2>{t("prog_h")}</h2><p class="body">{t("prog_p")}</p><div class="scroll" tabindex="0" role="region" aria-label="{html.escape(i["prog_h"][lang])}"><table><thead><tr>{th}</tr></thead><tbody>{prog}</tbody></table></div><p class="body">{t("prog_b")}</p>{code(one_more("tn-publications-mcp"), lang, "tn-publications-mcp")}<p class="body">{t("prog_g")}</p>{code(one_more("tn-geo-mcp"), lang, "tn-geo-mcp")}<p class="note">{t("prog_n")}</p></div></section>
<section class="doc"><div class="wrap"><h2>{t("tools_h")}</h2><p class="body">{t("tools_p")}</p><dl class="kv">{tools}</dl></div></section>
<section class="doc"><div class="wrap"><h2>{t("host_h")}</h2><p class="body">{t("host_p")}</p><div class="scroll" tabindex="0" role="region" aria-label="{html.escape(i["host_h"][lang])}"><table class="words"><thead><tr>{host_th}</tr></thead><tbody>{host}</tbody></table></div><ul class="go"><li><a href="{hosting}README.md">{t("host_all")}{ICONS["arrow-right"]}</a></li></ul></div></section>
<section class="doc"><div class="wrap"><h2>{t("fix_h")}</h2><div class="faq">{fix}</div><h3 class="sm">{t("more_h")}</h3><ul class="go">{more}</ul></div></section>"""


def figure(p, lang):
    f = p["fig"]
    out = []
    for i, r in enumerate(f["rows"]):
        name = m(r[0][lang], lang)
        if f["kind"] == "range":
            _, v, lo, hi = r
            pc = lambda x: f"{100 * x / f['max']:.2f}%"  # noqa: E731
            to = {"en": "to", "fr": "à", "ar": "إلى"}[lang]
            label = f"<b>{num(v, lang)}</b>" if v is not None else f"<b>{num(lo, lang)} {to} {num(hi, lang)}</b>"
            if v is not None and lo is not None:
                label += f" <em>{dict(en='range', fr='fourchette', ar='المدى')[lang]} {num(lo, lang)} {to} {num(hi, lang)}</em>"
            span = f'<i class="span" style="--a:{pc(lo)};--b:{pc(hi)}"></i>' if lo is not None else f'<i class="fill" style="--b:{pc(v)}"></i>'
            pt = f'<i class="pt" style="--a:{pc(v)}"></i>' if v is not None else ""
            out.append(f'<li><span class="lb">{name}</span><span class="vl">{label}</span><span class="tr">{span}{pt}</span></li>')
        elif f["kind"] == "dots":
            dots = "".join(f'<i{" class=on" if k < r[1] else ""} style="--k:{k}"></i>' for k in range(f["of"]))
            out.append(f'<li><span class="lb">{name}</span><span class="vl"><b>{r[1]}</b></span><span class="dots{" first" if i == 0 else ""}">{dots}</span></li>')
        else:
            out.append(f'<li><span class="lb">{name}</span><span class="vl"><b>{r[1]}</b></span><span class="tr"><i class="fill" style="--b:{r[1]}%"></i><i class="end"></i></span></li>')
    return f'<figure class="fig" data-play><figcaption>{m(f["unit"][lang], lang)}</figcaption><ul>{"".join(out)}</ul></figure>'


def examples(lang):
    r, x = C.RESEARCH, C.EXAMPLES
    t = lambda k: m(r[k][lang], lang)  # noqa: E731
    arts, cites = [], []
    for p in C.PAPERS:
        others = {"ar": "، "}.get(lang, ", ").join(f'<a href="{FILES}/files/{p["file"]}-paper-{l}.pdf" target="_blank" rel="noopener" hreflang="{l}">{m(r["also_names"][lang][l], lang)}</a>' for l in LANGS if l != lang)
        host = {q["host"]: q["url"] for q in SOURCES}
        used = "".join(f'<a href="{host[d]}" dir="ltr">{d}</a>' for d in p["data"])
        n = r["pages"][lang].replace("{n}", str(p["pages"][lang]))
        arts.append(f"""<article class="paper" id="{p["key"]}"><div class="words"><p class="kick">{m(p["topic"][lang], lang)}</p><h3 class="ask">{m(p["ask"][lang], lang)}</h3><p class="body">{m(p["find"][lang], lang)}</p>
<dl class="kv tight"><div><dt>{t("sure")}</dt><dd>{m(p["sure"][lang], lang)}</dd></div><div><dt>{t("files")}</dt><dd class="hosts">{used}</dd></div><div><dt>{t("also")}</dt><dd>{others}</dd></div></dl>
<div class="acts">{pdf(p["file"] + "-paper-" + lang + ".pdf", t("paper") + f' <small><bdi>PDF</bdi>{'،' if lang == 'ar' else ','} {m(n, lang)}</small>', lang)}{pdf(p["file"] + "-summary-" + lang + ".pdf", t("summary"), lang, "btn text")}</div></div>{figure(p, lang)}</article>""")
        cites.append(f'<li>{t("author")} (2026). <cite>{m(p["title"][lang], lang)}</cite>{"" if p["title"][lang][-1] in "?؟" else "."} {t("wp")}. <a href="{FILES}/files/{p["file"]}-paper-{lang}.pdf" target="_blank" rel="noopener">PDF</a></li>')
    asks = "".join(f'<li><p class="q still"><span>{m(q[lang], lang)}</span></p><code dir="ltr">{tool}</code></li>' for tool, q in x["asks"])
    jump = "".join(f'<li><a href="#{k}">{m(n, lang)}</a></li>' for k, n in zip(("ask", "place", "papers", "slides"), x["jump"][lang]))
    e = lambda k: m(x[k][lang], lang)  # noqa: E731
    return f"""<section class="hero sub"><div class="wrap"><div class="words"><h1>{lines(x["h1"][lang], lang)}</h1><p class="lead">{e("sub")}</p><ol class="jump">{jump}</ol></div>
<div class="stage" data-scene="sea" aria-hidden="true"></div></div></section>
<section class="part" id="ask"><div class="wrap"><h2>{e("ask_h")}</h2><p class="body">{e("ask_p")}</p><ul class="prompts">{asks}</ul></div></section>
<section class="part" id="place"><div class="wrap"><h2>{e("place_h")}</h2><p class="body">{e("place_p")}</p><div class="answers">{"".join(answer(k, lang) for k in C.PLACES)}</div><p class="note">{e("place_n")}</p></div></section>
<section class="part arts" id="papers"><div class="wrap"><div class="intro"><h2>{e("study_h")}</h2><p class="body">{t("sub")}</p><p class="body">{t("how_p")}</p></div>{"".join(arts)}
<details class="citebox"><summary>{t("cite_h")}</summary><ol class="cites">{"".join(cites)}</ol></details></div></section>
{deck(lang)}"""


def slide_text(s, lang):
    drop = {"Index", "الفهرس"}
    out = []
    for x in s["x"]:
        x = re.sub(r"\s*(Index|الفهرس)$", "", x).strip()
        if not x or x in drop:
            continue
        if " | " in x and lang == "ar":
            x = " | ".join(reversed(x.split(" | ")))
        out.append(x.replace(" | ", " · "))
    return out


def deck(lang):
    d = C.DECK
    t = lambda k: m(d[k][lang], lang)  # noqa: E731
    slides, n = SLIDES[lang], len(SLIDES[lang])
    items = []
    for i, s in enumerate(slides, 1):
        title = html.escape(s["t"].replace("\u00a0", " "))
        spots = "".join(f'<a href="#{k[4]}" style="left:{k[0]}%;top:{k[1]}%;width:{k[2]}%;height:{k[3]}%" tabindex="-1" aria-label="{t("slide")} {k[4]}"></a>' for k in s["l"])
        text = "".join(f"<p>{html.escape(x)}</p>" for x in slide_text(s, lang))
        items.append(f'<li id="{i}"{" class=on" if i == 1 else ""}><div class="pic"><img src="{FILES}/slides/{lang}/{i:02d}.webp" width="1600" height="900" alt="{title}" loading=lazy decoding="async">{spots}</div>'
                     f'<details class="tx"><summary>{t("text")}</summary><h3>{title}</h3>{text}</details></li>')
    toc, starts = [], d["starts"] + [n + 1]
    for k, name in enumerate(d["parts"][lang]):
        li = "".join(f'<li><a href="#{i}"><span>{i}</span>{html.escape(slides[i - 1]["t"].replace(chr(160), " "))}</a></li>' for i in range(starts[k], starts[k + 1]))
        toc.append(f'<details{" open" if k == 0 else ""}><summary>{m(name, lang)}</summary><ol>{li}</ol></details>')
    marks = "".join(f'<i style="--at:{(s - 1) / (n - 1):.4f}"></i>' for s in d["starts"])
    btn = lambda c, icon, k: f'<button type="button" class="{c}" aria-label="{t(k)}" title="{t(k)}">{ICONS[icon]}</button>'  # noqa: E731
    r = C.RESEARCH
    return f"""<section class="part deck" id="slides"><div class="wrap"><div class="dhead"><div class="intro"><h2>{m(r["deck_h"][lang], lang)}</h2><p class="body">{m(r["deck_p"][lang], lang)}</p></div><div class="acts">{pdf("presentation-" + lang + ".pdf", t("pdf"), lang)}</div></div>
<div class="viewer" data-viewer role="region" aria-roledescription="carousel" aria-label="{t("viewer")}" tabindex="0"><ol class="slides">{"".join(items)}</ol>
<div class="ctl">{btn("prev", "caret-left", "prev")}<p class="count" aria-live="polite"><b>1</b> / {n}</p>{btn("next", "caret-right", "next")}
<span class="seek"><input type="range" aria-label="{t("slide")}" min="1" max="{n}" value="1"><span class="marks">{marks}</span></span>
{btn("full", "corners-out", "full")}{btn("shut", "x", "close")}</div></div>
<p class="note">{t("hint")} {t("status")}</p>
<h3 class="sm">{t("contents")}</h3><div class="toc">{"".join(toc)}</div></div></section>"""


def why(lang):
    w = C.WHY
    t = lambda k: m(w[k][lang], lang)  # noqa: E731
    early = "".join(f"<div><dt>{y}</dt><dd>{m(x[lang], lang)}</dd></div>" for y, x in w["early"])
    now = "".join(f"<li><h3>{m(a, lang)}</h3><p>{m(b, lang)}</p></li>" for a, b in w["now"][lang])
    return f"""<section class="hero sub"><div class="wrap"><div class="words"><h1>{lines(w["h1"][lang], lang)}</h1><p class="lead">{t("sub")}</p></div>
<div class="stage" data-scene="glyph" data-glyph="{dict(en="85,000").get(lang, "85 000")}" aria-hidden="true"></div></div></section>
<section class="tale"><div class="wrap"><h2>{t("town_h")}</h2><p class="big-p">{t("town_p")}</p><p class="note">{t("town_s")}</p></div></section>
<section class="tale"><div class="wrap"><h2>{t("early_h")}</h2><dl class="kv years">{early}</dl></div></section>
<section class="tale pair"><div class="wrap"><div><h2>{t("hard_h")}</h2><p class="body">{t("hard_p")}</p><p class="body">{t("hard_p2")}</p></div>{figure(w, lang)}</div></section>
<section class="tale"><div class="wrap"><h2>{t("both_h")}</h2><p class="body">{t("both_p")}</p><p class="body">{t("both_p2")}</p></div></section>
<section class="tale"><div class="wrap"><h2>{t("built_h")}</h2><p class="big-p">{t("built_p")}</p><p class="body">{t("built_p2")}</p><div class="acts"><a class="btn red" href="{url("install", lang)}">{m(C.UI["install"][lang], lang)}</a><a class="btn ghost" href="{url("examples", lang)}">{m(C.HOME["res_all"][lang], lang)}</a></div></div></section>
<section class="tale"><div class="wrap"><h2>{t("now_h")}</h2><ul class="six three">{now}</ul></div></section>
<section class="end"><div class="wrap"><div class="stage" data-scene="file" aria-hidden="true"></div>
<h2>{t("end_h")}</h2><p class="body">{t("end_p")}</p><div class="acts"><a class="btn red" href="{C.REPO}/issues/new/choose">{t("tell")}</a><a class="btn ghost" href="{C.DOC}CONTRIBUTING.md">{t("code")}</a>{star(lang)}</div></div></section>"""


BODY = {"home": home, "why": why, "sources": sources, "examples": examples, "install": install}


def moved(slug, lang):
    """A page left at an earlier address, which sends the visitor on."""
    to = url("examples", lang)
    return f"""<!doctype html>
<html lang="{lang}" dir="{"rtl" if lang == "ar" else "ltr"}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>{html.escape(typo(C.META["examples"]["title"][lang], lang))}</title>
<link rel="canonical" href="{ORIGIN}{to}"><script>location.replace("{to}" + (location.hash || "{MOVED[slug]}"))</script><meta http-equiv="refresh" content="1;url={to}{MOVED[slug]}">
<link rel="stylesheet" href="{stamp("site.css")}"></head><body class="p-lost"><main class="wrap"><p><a href="{to}{MOVED[slug]}">{m(C.UI["examples"][lang], lang)}</a></p></main></body></html>
"""


def page(name, lang):
    scripts = f'<script src="{stamp("site.js")}" defer></script>' + (f'<script src="{stamp("viewer.js")}" defer></script>' if name == "examples" else "")
    field = '<canvas id="field" aria-hidden="true"></canvas>'
    return f"""<!doctype html>
<html lang="{lang}" dir="{"rtl" if lang == "ar" else "ltr"}">
<head>
{head(name, lang)}
</head>
<body class="p-{name}">
{field}
{header(name, lang)}
<main id="main">
{BODY[name](lang)}
</main>
{footer(name, lang)}
{scripts}
</body>
</html>
"""


def not_found():
    rows = "".join(f'<p lang="{l}" dir="{"rtl" if l == "ar" else "ltr"}"><b>{m(C.NOT_FOUND[l][0], l)}</b><a href="{url("home", l)}">{m(C.NOT_FOUND[l][1], l)}</a></p>' for l in LANGS)
    return f"""<!doctype html>
<html lang="en" dir="ltr">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="robots" content="noindex"><meta name="theme-color" content="#0A0B0D">
<title>Page not found: Tunisia Open Data MCP</title>
<link rel="icon" type="image/svg+xml" href="{FILES}/icon.svg"><link rel="stylesheet" href="{stamp("site.css")}">
<script>document.documentElement.classList.add("js")</script>
</head>
<body class="p-lost"><canvas id="field" aria-hidden="true"></canvas><main id="main" class="wrap"><h1 class="vh">404</h1><div class="stage" data-scene="glyph" data-glyph="404" aria-hidden="true"></div>{rows}</main>
<script src="{stamp("site.js")}" defer></script></body>
</html>
"""


def sitemap():
    locs = [ORIGIN + url(p, l) for p in PAGES for l in LANGS]
    locs += [f"{ORIGIN}{FILES}/files/{f.name}" for f in sorted((SITE / "files").glob("*.pdf"))]
    return '<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n' + "".join(f"<url><loc>{u}</loc></url>\n" for u in locs) + "</urlset>\n"


def llms():
    out = ["# Tunisia Open Data MCP", "", "> " + C.META["home"]["desc"]["en"], "", "## Pages", ""]
    out += [f"- [{C.META[p]['title']['en']}]({ORIGIN}{url(p, 'en')}): {C.META[p]['desc']['en']}" for p in PAGES]
    out += ["", "## Working papers", ""] + [f"- [{p['title']['en']}]({ORIGIN}{FILES}/files/{p['file']}-paper-en.pdf): {p['find']['en']}" for p in C.PAPERS]
    out += ["", "## Source", "", f"- [Repository]({C.REPO})", ""]
    return "\n".join(out)


def outputs():
    """Each file to write: its name in docs/site/pages, its address on the site, its text."""
    for lang in LANGS:
        for p in PAGES:
            yield f"{lang}-{p}.html", url(p, lang)[len(BASE):], page(p, lang)
        for slug in MOVED:
            yield f"{lang}-{slug.strip('/')}.html", f"/{'' if lang == 'en' else lang + '/'}{slug}", moved(slug, lang)
    yield "404.html", "/404.html", not_found()
    yield "sitemap.xml", "/sitemap.xml", sitemap()
    yield "llms.txt", "/llms.txt", llms()


def main():
    stale, dest = [], SITE / "pages"
    dest.mkdir(exist_ok=True)
    preview, only_preview = option("--preview"), "--sources" in sys.argv
    if preview:
        top = preview / BASE.strip("/")
        shutil.rmtree(top, ignore_errors=True)
        for d in ("files", "fonts", "icons", "logos", "share", "slides"):
            shutil.copytree(SITE / d, top / "docs/site" / d)
        for f in ("site.css", "site.js", "viewer.js", "icon.svg"):
            shutil.copy(SITE / f, top / "docs/site" / f)
    for name, address, text in outputs():
        if "{{" in text or "{%" in text:
            raise SystemExit(f"{name}: Jekyll would read {{{{ or {{% as a template")
        full = f"---\nlayout: null\npermalink: {address}\n---\n{text}"
        f = dest / name
        if "--check" in sys.argv:
            if not f.exists() or f.read_text(encoding="utf-8") != full:
                stale.append(name)
        elif not only_preview:
            f.write_text(full, encoding="utf-8", newline="\n")
        if preview:
            o = top / (address.strip("/") + "/index.html" if address.endswith("/") else address.strip("/"))
            o = top / "index.html" if address == "/" else o
            o.parent.mkdir(parents=True, exist_ok=True)
            o.write_text(text, encoding="utf-8", newline="\n")
    if stale:
        raise SystemExit("stale pages, run python3 docs/site/source/build.py: " + ", ".join(stale))


if __name__ == "__main__":
    main()
