"""Every number on the recorded PDF pages with its place, read by a program that is not ours.

    python3 fixtures/publications/second-reader-places.py > fixtures/publications/second-reader-places.tsv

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

here = pathlib.Path(__file__).parent
print("# file\tleft\tright\tfoot\tnumber")
for name in FILES:
    page = subprocess.run(
        ["pdftotext", "-bbox", "-l", "1", here / name, "-"], check=True, capture_output=True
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
    for left, right, foot, text in joined:
        in_a_sentence = any(
            abs(other[2] - foot) < 1
            and not NUMBER.fullmatch(other[3])
            and (-0.5 < left - other[1] < 6 or -0.5 < other[0] - right < 6)
            for other in joined
        )
        if NUMBER.fullmatch(text) and not in_a_sentence:
            print(name, f"{left:.2f}", f"{right:.2f}", f"{foot:.2f}", text, sep="\t")
