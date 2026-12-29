# Organise with the outline and sections

## The outline

The **Outline** on the left of the page lists everything in your report, in order. Headings are shown with **H1** to **H6**, and the text under a heading is indented below it. To show or hide the outline, click **Outline** on the **Layout** or **View** tab of the ribbon.

![The outline panel beside the page, listing the report's sections and blocks](img/outline.jpg)

- **Jump to a part:** click its line in the outline.
- **Fold a heading:** click the small arrow before it to hide what is under it. **Fold all** and **Show all** at the top do this for the whole report.
- **Move a block:** hold the mouse over its line and click **↑** or **↓**. A heading takes all the text under it along. You can also drag a line onto another line, or press `Alt+Shift+Up` and `Alt+Shift+Down` in the page.
- **Copy a block:** click **⧉**.
- **Delete a block:** click **✕**, or select its line and press `Delete`.

Every change in the outline is an ordinary edit, so `Ctrl+Z` puts it back.

## Sections and master pages

A **section** is a run of pages with the same look. A typical report has three: a cover, a short front part (summary, contents), and the main body.

Each section uses a **master page**, which sets the paper size, the margins, and the header and footer. DocuGrid comes with four:

- **Cover:** no header or footer.
- **Front Matter:** a footer with the page number.
- **Report Body:** a header, and a footer with the page number.
- **Wide Landscape:** pages turned on their side, for wide tables.

### Add a section

1. Click anywhere in the section that the new one should follow.
2. Click **+ New section after this one** under the outline, or **Section** on the **Insert** tab.
3. The new section starts on a new page, with the **Report Body** master page. The cursor is in it, ready to type.

For a cover or a page that you design yourself, see [Draw a cover or a free-layout page](free-layout.md).

### Name a section and pick its master page

1. Click anywhere in the section.
2. Under the outline, in **This section**, type a **Section name**. It is shown in the outline.
3. Pick a **Master Page**.

To change the paper, the margins or the design of a master page, see [Set up and design the page](page-setup.md).

### Change a header or footer

1. Click **Insert** › **Header and footer** and choose **Header of this page** or **Footer of this page**. You can also double-click the top or bottom margin of a page.
2. A box opens with three parts: **Start**, **Centre** and **End** (left, middle and right on a left-to-right page). Type the text you want in each.
3. To add the page number, the number of pages, the report title or the section's name, click a button after **Insert:**. **Picture…** adds a logo and **Date…** today's date. It shows as `{page}`, `{pages}`, `{title}` or `{section}`; the PDF prints the real value there. For example, `Page {page} of {pages}`.
4. Click **Done** or press **Enter**. **Escape** or **Cancel** leaves it as it was.

The header and footer belong to the master page, so every section on that master page changes. Press **Ctrl+Z** straight after to take the change back.

## Page columns

A section can flow its text in up to four columns, like a newsletter.

1. Click in the section.
2. On the **Layout** tab, click **Columns** and pick how many, and the gap between them.
3. To make one block, such as a heading or a wide table, run across all the columns, click in it and click **Span columns**.
4. To start the next column early, press `Ctrl+Shift+Enter`.

On the last page of a run of columns, the text is shared out so the columns end at about the same height, and a heading after the columns stays on that page. Arabic text fills its columns from the right, and is shared out the same way.
