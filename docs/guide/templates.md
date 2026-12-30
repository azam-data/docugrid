# Start from a template

A template is a ready-made start for a letter, a memo or a report: the page design, the logo, the headings and the places to fill in. DocuGrid comes with eight, in the **templates** folder next to the program:

- **Letterhead:** a blank page with your logo and address line.
- **Formal letter:** date, recipient, subject and a signature block.
- **Internal memo:** to, from, date and subject, then the message and the actions.
- **Quarterly report:** a cover page, a contents page and numbered sections, with sample figures, a chart and live values.
- **Report with a bold cover:** a cover on a dark colour, a contents page and numbered sections.
- **Report with a picture cover:** the same with a picture across the top of the cover and the main points beside the title.
- **Flyer for an event:** one page with the date, the place, the programme and how to sign up.
- **Flyer for a product or service:** one page with a headline, a picture, three benefits and how it works.

## Make a report from a template

1. Click **From template** at the top. The templates show with a small picture of their first page.
2. Click the one you want. For one kept somewhere else, click **Open a template file…** and pick its `.json` file.
3. Fill in the fields. Those marked * are needed. Any you leave empty show their name in square brackets, such as **[Copy to]**, so you can fill them in later.
4. Click **Make document**. The new report opens, not yet saved. Click **Save As** to keep it.

Change the logo and the company name in the examples to your own before you use them: open the template's folder, put your logo file there with the same name, and change the text in the `.json` file with Notepad.

## Change a cover or a flyer

The covers and flyers are free-layout pages: each thing stands in a frame of its own that you can move, resize and recolour. See [Draw a cover or a free-layout page](free-layout.md).

- **Your own picture:** click the drawing's border and press `Delete`. Then click **Picture** on the **Frame** tab, drag where the drawing was, and pick your file.
- **A long title:** text that does not fit its frame is cut off. The **Frames** list warns you. Make the frame taller or the letters smaller.
- **A cover for a report you already have:** make a report from the template, then copy your text into it. Or add the cover to your file as a document of its own (**+ New** › **From a template…**) and export the group as one PDF. See [Keep several documents in one file](several-documents.md).

## Make your own template

The file **TEMPLATE-GUIDE.md** in the templates folder explains every part of a template: text, tables, charts, live values, styles and the look. It is written so that you can give it to an AI model such as Claude or ChatGPT with your request, for example "a letter for our branch with our logo, the date, the customer's name and account number", and get a template back.

Then check it. In the DocuGrid folder, open a Command Prompt and type:

```
dgd template check C:\Templates\my-letter.json
```

It says "The template is fine.", or lists each problem and where it is. Paste the list back to the AI model and ask it to fix them all. **From template** does the same check and shows the same list.

To see your template in the list, put its folder in DocuGrid's **templates** folder. When you move to a new version of DocuGrid, copy your own templates over to the new version's folder.

> Tip: Keep each template in its own folder, with its pictures next to it.

## Put your own figures in

A template can come with tables, charts and live values, filled with sample figures. A bar at the top names the tables that still have them.

1. Click **Show** on the bar. The first of those tables opens in **Tables & Calc**.
2. Type your figures over the samples, or paste them in. The charts and the values in the text follow.
3. If the template has pivot tables, click **Refresh All Data** at the top to work them out again.

If a table is right as it is, click **Keep these figures**. An exported PDF or Word file also tells you while sample figures are left.
