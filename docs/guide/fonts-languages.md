# Fonts, Bangla and Arabic

## The document font

The **document font** is used for all the text in the report, unless you pick another font for some words.

1. Open the **Layout** tab of the ribbon.
2. Pick a font in the **Document font** box.

The list has three groups:

- **Bundled with DocuGrid:** fonts that come with the app. Every PC can show them.
- **On this PC:** fonts installed on your computer.
- **In this document:** fonts saved inside this report, so it looks the same on every PC.

## What the file keeps of a font

When you use a font from your PC, DocuGrid saves a copy of it inside the report when you save. Someone who opens the report on another PC sees the same letters.

To keep the file small, the copy holds only:

- the font styles that the report uses, such as regular and bold,
- the letters that the report uses, with all English letters, digits and common signs.

The text of the report is never changed by this. If your font's licence does not allow a copy in the file, only the PDF has it.

**Typing a new letter.** On a PC that has the font, just type: the letter goes into the copy when you save. On a PC without the font, a letter that the copy does not have is shown in **Noto Sans**, and a note names the font and the letter. Nothing is lost. Save the report on a PC that has the font, and the letter is in that font again.

## Keep whole fonts

Choose this when someone without your font will go on writing the report. They can then type any letter in it, and use bold and italic.

1. Open the **Layout** tab and click **Fonts in the file**. The window lists the fonts of your PC that the report uses, and how the file holds each.
2. Tick **Keep whole fonts in this report** and click **Apply**.
3. Save the report.

- Do this on a PC that has the font. A PC without it cannot make a copy whole again, and the window says so. The choice is remembered, and it is done when the report is saved on a PC that has the font.
- The file gets much larger, often by 1 MB or more for a font. If the fonts together would take more than 60 MB, only the letters used are kept, and the window says so.
- To make the file small again, take the tick away and save on a PC that has the font.

> An older DocuGrid cannot open a report that was saved with a font from your PC by this version. To send it to someone with an older one, set the fonts to Noto and save a copy, or send the PDF.

## A different font or size for some words

1. Select the words.
2. On the **Home** tab, pick a font in the **Font** box, or a size in the **Size** box.

## Writing in Bangla or Arabic

Type with your Windows keyboard for that language, as you would anywhere else. DocuGrid joins the letters correctly in the editor and in the PDF.

![A report with an English paragraph, a Bangla paragraph and an Arabic paragraph written right to left](img/languages.jpg)

- If the document font does not have Bangla or Arabic letters, DocuGrid uses the Noto font for those letters, so they never turn into empty boxes.
- Arabic letters run from right to left by themselves, but the paragraph still starts at the left edge. To start an Arabic paragraph at the right edge, click in it and click the **⇄** button on the **Home** tab until DocuGrid says **RTL**. Each click moves to the next choice: **automatic**, **LTR** (left to right) or **RTL** (right to left).
- The **Lang** box on the **Home** tab tells DocuGrid which language a paragraph is in. Leave it on **Lang auto** for most text. Setting it marks the paragraph's language in the PDF, which helps screen readers read it aloud correctly.

> When you copy Bangla text out of a PDF, some PDF readers add a space inside a word. The PDF itself is correct; the extra space comes from the reader.
