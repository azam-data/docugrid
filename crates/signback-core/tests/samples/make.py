#!/usr/bin/env python3
"""Writes the sample PDFs of the tests for PDFs that DocuGrid did not make.

    python3 make.py        # needs reportlab and LibreOffice (soffice)

They are kept in the repository, so the tests need neither program.

- letter.pdf  LibreOffice Writer, US Letter: 1 a letter with a table and a
  signature line, 2 its terms.
- forms.pdf   ReportLab, A4, fonts not embedded: 1 and 2 are the same form
  filled in differently, 3 and 4 the same form not filled in (alike), 5 a
  landscape page with a table and bars, 6 two words on an empty page, 7 an
  empty page.
"""

import html
import os
import subprocess
import tempfile

from reportlab.lib import colors
from reportlab.lib.pagesizes import A4, landscape
from reportlab.pdfgen import canvas

HERE = os.path.dirname(os.path.abspath(__file__))
WORDS = (
    "the branch keeps a copy of each signed agreement and sends another to the "
    "customer within five working days unless both sides agree in writing to a "
    "later date which the register then shows beside the name of the officer who "
    "allowed it together with any fee that was waived or charged for the change"
).split()


def words(seed, n):
    out = []
    for i in range(n):
        seed = (seed * 1103515245 + 12345) % 2**31
        out.append(WORDS[(seed >> 8) % len(WORDS)])
    text = " ".join(out)
    return text[0].upper() + text[1:] + "."


def letter():
    rows = "".join(
        f"<tr><td>{name}</td><td align=right>{amount}</td><td align=right>{rate} %</td></tr>"
        for name, amount, rate in [
            ("Term loan", "1,250,000.00", "9.25"),
            ("Working capital", "480,500.00", "10.10"),
            ("Guarantee", "75,000.00", "1.50"),
        ]
    )
    paras = "".join(f"<p>{html.escape(words(s, 48))}</p>" for s in (3, 14, 15))
    terms = "".join(f"<li><p>{html.escape(words(s, 40))}</p></li>" for s in range(92, 101))
    page = f"""<html><head><style>
      @page {{ size: 8.5in 11in; margin: 0.9in }}
      body {{ font-family: 'Liberation Serif'; font-size: 11pt }}
      h1, h2 {{ font-family: 'Liberation Sans' }}
    </style></head><body>
    <h1>Northfield Trading Company</h1>
    <p>12 Harbour Road, Northfield. Reference NT-2041.</p>
    <h2>Confirmation of facilities</h2>{paras}
    <table border=1 cellpadding=4 width=100%><tr><th>Facility</th><th>Amount</th><th>Rate</th></tr>{rows}</table>
    <p>{html.escape(words(65, 40))}</p>
    <p><br><br><br></p>
    <p>Signed: ______________________________ &nbsp; Date: ______________</p>
    <h2 style="page-break-before: always">Terms</h2><ol>{terms}</ol></body></html>"""
    with tempfile.TemporaryDirectory() as d:
        source = os.path.join(d, "letter.html")
        with open(source, "w", encoding="utf-8") as f:
            f.write(page)
        subprocess.run(
            ["soffice", "--headless", "--convert-to", "pdf:writer_web_pdf_Export", "--outdir", HERE, source],
            check=True,
        )


def form(c, filled):
    w, h = A4
    c.setFillColor(colors.HexColor("#1f4e79"))
    c.rect(40, h - 90, w - 80, 40, fill=1, stroke=0)
    c.setFillColor(colors.white)
    c.setFont("Helvetica-Bold", 16)
    c.drawString(52, h - 76, "Account opening form")
    c.setFillColor(colors.black)
    c.setFont("Helvetica", 10)
    y = h - 125
    for label in ["Name", "Address", "Town", "Occupation", "Tax number", "Telephone", "Branch", "Account type"]:
        c.drawString(48, y, label)
        c.rect(150, y - 6, 380, 18)
        if filled:
            c.setFont("Courier", 10)
            c.drawString(156, y, filled[label])
            c.setFont("Helvetica", 10)
        y -= 28
    c.setFont("Times-Roman", 10)
    for s in range(6):
        text = words(s + 200, 34)
        c.drawString(48, y, text[:95])
        c.drawString(48, y - 13, text[95:190])
        y -= 32
    c.setFont("Helvetica", 10)
    c.line(330, 110, 530, 110)
    c.drawString(330, 96, "Signature of the applicant")
    c.showPage()


def forms():
    c = canvas.Canvas(os.path.join(HERE, "forms.pdf"), pagesize=A4, invariant=1)
    c.setTitle("Forms")
    keys = ["Name", "Address", "Town", "Occupation", "Tax number", "Telephone", "Branch", "Account type"]
    form(c, dict(zip(keys, ["R. Alder", "4 Mill Lane", "Northfield", "Carpenter", "NF 20 41 88", "0100 555 014", "Harbour Road", "Savings"])))
    form(c, dict(zip(keys, ["Jo Winter", "118 Station Street, flat 6", "Eastbridge", "Teacher", "EB 77 10 03", "0100 555 922", "Market Square", "Current"])))
    form(c, None)
    form(c, None)
    w, h = landscape(A4)
    c.setPageSize((w, h))
    c.setFont("Helvetica-Bold", 14)
    c.drawString(40, h - 50, "Stock by warehouse")
    c.setFont("Helvetica", 9)
    seed = 7
    for r in range(16):
        for col in range(7):
            seed = (seed * 1103515245 + 12345) % 2**31
            text = f"Item {r + 1:02}" if col == 0 else f"{(seed >> 8) % 90000 / 10:,.1f}"
            c.drawRightString(110 + col * 62, h - 80 - r * 17, text)
        c.setLineWidth(0.4)
        c.line(40, h - 84 - r * 17, 490, h - 84 - r * 17)
        c.setFillColor(colors.HexColor("#c55a11"))
        c.rect(530, h - 83 - r * 17, 20 + (seed >> 12) % 220, 9, fill=1, stroke=0)
        c.setFillColor(colors.black)
    c.drawString(40, 90, "Counted by: ____________________________")
    c.showPage()
    c.setPageSize(A4)
    c.setFont("Helvetica", 11)
    c.drawString(60, 780, "Annex B")
    c.showPage()
    c.showPage()
    c.save()


if __name__ == "__main__":
    forms()
    letter()
