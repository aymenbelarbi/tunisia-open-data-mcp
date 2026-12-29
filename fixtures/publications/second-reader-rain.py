"""The table of a full rainfall report, read by a program that is not ours.

    python3 fixtures/publications/second-reader-rain.py > fixtures/publications/second-reader-rain.tsv

Needs Poppler's `pdftotext` (24.02 was used), which shares no code with lopdf and pdf-extract. One
line per row of figures: the file, the page, how many heads stand over it, the name as the page has
it, and the 13 figures in the order of their printed numbers, 1 to 13. A cell without a figure is
empty. The line over each table numbers its columns, `13=(5/12)*100` to `1`, and a figure
belongs to the number it stands nearest to.
"""

import html
import pathlib
import re
import subprocess
import sys
import unicodedata

FILES = [
    "onagri/pluviometrie-2026-12-25.pdf",
    "onagri/pluviometrie-2026-10-11.pdf",
    "onagri/pluviometrie-2018-02-06.pdf",
]
WORD = re.compile(
    r'<word xMin="([-\d.]+)" yMin="([-\d.]+)" xMax="([-\d.]+)" yMax="([-\d.]+)">(.*?)</word>', re.S
)
MARKS = re.compile("[\u200e\u200f\u202a-\u202e\u2066-\u2069\x00-\x1f]")
FIGURE = re.compile(r"-?\d+([.,]\d+)?%?|#DIV/0!")

here = pathlib.Path(__file__).parent


def lines(path):
    """The words of each page, in lines from the top."""
    text = subprocess.run(["pdftotext", "-bbox", path, "-"], check=True, capture_output=True).stdout
    for page in text.decode("utf-8", "replace").split("<page ")[1:]:
        words = []
        for left, top, right, foot, word in WORD.findall(page):
            word = MARKS.sub("", html.unescape(word)).replace("\u00a0", " ").strip()
            if word:
                words.append((float(foot), float(left), float(right), word))
        words.sort()
        rows = []
        for word in words:
            if rows and word[0] - rows[-1][-1][0] < 2.0:
                rows[-1].append(word)
            else:
                rows.append([word])
        yield [sorted(row, key=lambda word: word[1]) for row in rows]


def numbered(row):
    """Where the 13 columns stand, by their printed number, when this line numbers them."""
    text = " ".join(word[3] for word in row)
    if not re.search(r"(^| )13 ?=|= ?13( |$)", text):
        return None
    places = {}
    for _, left, right, word in row:
        for part in word.split("="):
            if re.fullmatch(r"\d\d?", part) and 1 <= int(part) <= 13:
                places.setdefault(int(part), (left + right) / 2)
    return places if sorted(places) == list(range(1, 14)) else None


def rows(path):
    # A head at the foot of a page is that of the rows on the next.
    columns, table = None, 0
    for number, page in enumerate(lines(path), 1):
        for row in page:
            found = numbered(row)
            if found:
                columns, table = found, table + 1
                continue
            if not columns:
                continue
            edge = columns[1] + (columns[1] - columns[2]) / 2
            cells, name = {}, []
            for _, left, right, word in row:
                middle = (left + right) / 2
                if middle > edge:
                    name.append(word)
                elif FIGURE.fullmatch(word):
                    at = min(columns, key=lambda column: abs(columns[column] - middle))
                    cells[at] = cells[at] + " " + word if at in cells else word
            # Poppler gives each word as it stands on the page, its last letter first.
            name = " ".join(word[::-1] for word in reversed(name))
            name = unicodedata.normalize("NFKC", name)
            if len(cells) >= 3 and re.search("[\u0600-\u06ff]", name):
                yield number, table, name, [cells.get(at, "") for at in range(1, 14)]


if __name__ == "__main__":
    files = sys.argv[1:] or [str(here / name) for name in FILES]
    print("# file\tpage\thead\tname\tfigures")
    for path in files:
        name = "/".join(pathlib.Path(path).parts[-2:])
        for page, table, label, figures in rows(path):
            print(name, page, table, label, "|".join(figures), sep="\t")
