"""Every number on the recorded PDF pages with its place, read by a program that is not ours.

    python3 fixtures/publications/second-reader-places.py > fixtures/publications/second-reader-places.tsv

    python3 fixtures/publications/second-reader-places.py lines > fixtures/publications/second-reader-bulletins.tsv

    python3 fixtures/publications/second-reader-places.py energy > fixtures/publications/second-reader-energy.tsv

    python3 fixtures/publications/second-reader-places.py balances > fixtures/publications/second-reader-balances.tsv

The second form gives the recorded pages of two bulletins, one line of figures a line: the file, the
page, and the numbers from left to right. The third does the same for three energy reports, the fourth for
three yearly energy balances.

Needs Poppler's `pdftotext` (24.02 was used), which shares no code with lopdf and pdf-extract.
One line per number: the file, its left and right edges and its foot in points from the left and
from the bottom of the page, and the number as printed. Poppler gives words, so `14` and `390,0`
are put together here when less than 4.5 points lie between them. A number that stands in a
sentence, such as the year of a heading, is left out.
"""

import html
import pathlib
import re
import subprocess
import sys

FILES = [
    "energiemines/conjoncture-2026-10-page-5.pdf",
    "finances/bulletin-2025-12-page-6.pdf",
    "onagri/pluviometrie-2026-12-25.pdf",
]
WORD = re.compile(
    r'<word xMin="([-\d.]+)" yMin="[-\d.]+" xMax="([-\d.]+)" yMax="([-\d.]+)">(.*?)</word>', re.S
)
MARKS = re.compile("[\u200e\u200f\u202a-\u202e\u2066-\u2069\x00-\x1f]")
NUMBER = re.compile(r"-?(\d+|\d{1,3}( \d{3})+)([.,]\d+)?%?")
BULLETINS = {
    "finances/bulletin-2025-12.pdf": [5, 6, 7, 8, 9, 10, 11],
    "finances/bulletin-2019-03.pdf": [5, 7, 9],
}
ENERGY = {
    "energiemines/conjoncture-2026-10.pdf": [5, 8, 17, 20, 25, 27, 32, 35],
    "energiemines/conjoncture-2024-03.pdf": [5, 8, 17, 19, 24, 26, 31, 34],
    "energiemines/conjoncture-2017-09.pdf": [6, 10, 17, 19, 22, 24],
}
BALANCES = {
    "energiemines/bilan-2025.pdf": [2, 3],
    "energiemines/bilan-2021.pdf": [2],
    "energiemines/bilan-2010.pdf": [1],
}
LINES = {"lines": BULLETINS, "energy": ENERGY, "balances": BALANCES}

here = pathlib.Path(__file__).parent


def pieces(name, number):
    """The words of a page, with the parts of one number put together."""
    page = subprocess.run(
        ["pdftotext", "-bbox", "-f", str(number), "-l", str(number), here / name, "-"],
        check=True,
        capture_output=True,
    ).stdout.decode("utf-8", "replace")
    height = float(re.search(r'<page width="[\d.]+" height="([\d.]+)"', page)[1])
    words = []
    for left, right, low, text in WORD.findall(page):
        text = MARKS.sub("", html.unescape(text)).replace("\u00a0", " ").strip()
        if text:
            words.append([float(left), float(right), height - float(low), text])
    words.sort(key=lambda word: (-round(word[2]), word[0]))
    joined = []
    for word in words:
        last = joined[-1] if joined else None
        near = last and abs(last[2] - word[2]) < 1 and -0.5 < word[0] - last[1]
        if near and word[0] - last[1] < 4.5 and re.fullmatch(r"-?\d{1,3}( \d{3})*", last[3]) and re.fullmatch(r"\d{3}([.,]\d+)?%?", word[3]):
            last[1], last[3] = word[1], f"{last[3]} {word[3]}"
        elif near and word[0] - last[1] < 6 and word[3] == "%" and last[3][-1].isdigit():
            last[1], last[3] = word[1], f"{last[3]}%"
        elif near and word[0] - last[1] < 2.5 and last[3] == "-" and word[3][0].isdigit():
            last[1], last[3] = word[1], f"-{word[3]}"
        else:
            joined.append(word)
    return joined


if len(sys.argv) == 2 and sys.argv[1] in LINES:
    print("# file\tpage\tnumbers")
    for name, numbers in LINES[sys.argv[1]].items():
        for number in numbers:
            lines = []
            for left, _, foot, text in pieces(name, number):
                text = text.strip("()")
                if not NUMBER.fullmatch(text):
                    continue
                if lines and abs(lines[-1][0] - foot) < 2.6:
                    lines[-1][1].append((left, text))
                else:
                    lines.append((foot, [(left, text)]))
            for _, line in lines:
                print(name, number, "|".join(text for _, text in sorted(line)), sep="\t")
    sys.exit()

print("# file\tleft\tright\tfoot\tnumber")
for name in FILES:
    joined = pieces(name, 1)
    for left, right, foot, text in joined:
        in_a_sentence = any(
            abs(other[2] - foot) < 1
            and not NUMBER.fullmatch(other[3])
            and (-0.5 < left - other[1] < 6 or -0.5 < other[0] - right < 6)
            for other in joined
        )
        if NUMBER.fullmatch(text) and not in_a_sentence:
            print(name, f"{left:.2f}", f"{right:.2f}", f"{foot:.2f}", text, sep="\t")
