# Put live numbers in your sentences

A **live value** is a number in a sentence that comes from Tables & Calc, such as *Deposits grew to ৳ 1,245 crore*. When the number in Calc changes, the sentence changes with it. You never copy numbers by hand, so the text and the tables always agree.

## The easy way: name the cell

1. In **Tables & Calc**, click the cell with the number.
2. Type a name in the name box at the top left, such as *TotalDeposits*, and press `Enter`. (Or use **Name cells** on the **Formulas** tab.)
3. Go back to the Document panel and click in a sentence where the number should go.
4. Type `=`. A small box opens.
5. Type the name, *TotalDeposits*. The box shows **Value now:** and the number.
6. Click **Insert value**, or press `Enter`.

The number appears in a shaded box in the sentence. In the PDF it looks like ordinary text.

![The box for a live value, showing the value of the name typed](img/live-value.jpg)

## Other ways to point at a number

In the same box you can type:

- A cell on a sheet, such as `Summary!C2`.
- A setting of the document, such as `Settings[Period]`. See [Keep several documents in one file](several-documents.md).
- A column of a table, such as `Capital[Total]`, when it holds one value. Click a table's column in the list under the box to fill it in.

If the box says the reference **does not resolve to one value**, it points at more than one cell, or at nothing. Pick one cell instead.

To type an ordinary = sign, press `Esc` when the box opens.

## When a value breaks

If someone deletes the table or cell a value uses, the value shows as broken, and the top bar says how many things are **to fix before export**. The PDF cannot be made until they are fixed. See [Export or print a report](export-pdf.md).

## Add a small chart in the sentence

A sparkline is a chart the size of a word. On the **Insert** tab, click **Sparkline**, pick a column of numbers or type a range such as `Sheet1!B2:M2`, choose a line or bars, and click **Insert**. It follows the numbers in Tables & Calc. Double-click it to change it.
