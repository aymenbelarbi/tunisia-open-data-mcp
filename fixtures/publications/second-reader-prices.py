#!/usr/bin/env python3
"""The figures of the recorded price files as Python's own HTML parser reads them.

It shares no code with the reader of this project. Run it from this folder:

    python3 -I second-reader-prices.py > second-reader-prices.tsv
"""

import re
from html.parser import HTMLParser

FILES = ["2026-07", "2026-04", "2024-10", "2024-02"]
# The column a value begins in, in these four files.
COLUMNS = {3: 0, 5: 1, 7: 2, 10: 3, 14: 4, 16: 5, 17: 6}
GROUPS = {"الغلال", "الخضر", "الأسماك"}


class Cells(HTMLParser):
    """Every table, as rows of [colspan, rowspan, text]; a text belongs to the innermost cell."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.open, self.closed = [], []

    def handle_starttag(self, tag, attributes):
        attributes = dict(attributes)
        if tag == "table":
            self.open.append([])
        elif tag == "tr" and self.open:
            self.open[-1].append([])
        elif tag == "td" and self.open and self.open[-1]:
            spans = [int(attributes.get(name) or 1) for name in ("colspan", "rowspan")]
            self.open[-1][-1].append([*spans, ""])

    def handle_endtag(self, tag):
        if tag == "table" and self.open:
            self.closed.append(self.open.pop())

    def handle_data(self, data):
        if self.open and self.open[-1] and self.open[-1][-1]:
            self.open[-1][-1][-1][2] += data


def placed(table):
    """Each row's texts by the column they begin in."""
    taken = set()
    for at, row in enumerate(table):
        column, texts = 0, {}
        for wide, high, text in row:
            while (at, column) in taken:
                column += 1
            taken.update((at + i, column + j) for i in range(high) for j in range(wide))
            text = " ".join(text.split())
            if text:
                texts[column] = text
            column += wide
        yield texts


print("month\tgroup\tproduct\tdays\tprice change\tprice before\tprice\tsupply change\tquantity before\tquantity")
for month in FILES:
    cells = Cells()
    with open(f"onagri/bir-el-kassaa-{month}.html", encoding="utf-8") as file:
        cells.feed(file.read())
    group = None
    for table in cells.closed:
        for row in placed(table):
            if set(row.values()) & GROUPS:
                group = next(iter(row.values()))
            elif 19 in row and 3 in row:
                values = [""] * 7
                for column, text in row.items():
                    if column != 19:
                        values[COLUMNS[column]] = re.sub("[ %]", "", text)
                print(month, group, row[19], *values, sep="\t")
