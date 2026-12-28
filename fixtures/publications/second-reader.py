"""Every number of the finance ministry's six workbooks, read by a program that is not ours.

    pip install xlrd==2.0.2
    python3 fixtures/publications/second-reader.py > fixtures/publications/second-reader.tsv

xlrd shares no code with calamine, which this project uses. One line per row that holds a
number: the file, the row as Excel counts it, then `column=value` for each number in it. A value
is the shortest decimal text that reads back as the stored double.
"""

import pathlib

import xlrd


def letters(index):
    name = ""
    index += 1
    while index:
        index, rest = divmod(index - 1, 26)
        name = chr(65 + rest) + name
    return name


here = pathlib.Path(__file__).parent / "finances"
for path in sorted(here.glob("*.xls")):
    sheet = xlrd.open_workbook(path).sheet_by_index(0)
    for row in range(sheet.nrows):
        numbers = [
            f"{letters(column)}={cell.value!r}"
            for column, cell in enumerate(sheet.row(row))
            if cell.ctype == xlrd.XL_CELL_NUMBER
        ]
        if numbers:
            print(path.name, row + 1, *numbers, sep="\t")
