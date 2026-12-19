# Start from a template

A template is a ready-made start for a letter, a memo or a report: the page design, the logo, the headings and the places to fill in. DocuGrid comes with four, in the **templates** folder next to the program:

- **Letterhead:** a blank page with your logo and address line.
- **Formal letter:** date, recipient, subject and a signature block.
- **Internal memo:** to, from, date and subject, then the message and the actions.
- **Quarterly report:** a cover page, a contents page and numbered sections.

## Make a report from a template

1. Click **From template** at the top.
2. Pick the template's `.json` file, for example `templates\internal-memo\internal-memo.json`.
3. Fill in the fields. Those marked * are needed. Any you leave empty show their name in square brackets, such as **[Copy to]**, so you can fill them in later.
4. Click **Make document**. The new report opens, not yet saved. Click **Save As** to keep it.

Change the logo and the company name in the examples to your own before you use them: open the template's folder, put your logo file there with the same name, and change the text in the `.json` file with Notepad.

## Make your own template

The file **TEMPLATE-GUIDE.md** in the templates folder explains every part of a template. It is written so that you can give it to an AI model such as Claude or ChatGPT with your request, for example "a letter for our branch with our logo, the date, the customer's name and account number", and get a template back.

Then check it. In the DocuGrid folder, open a Command Prompt and type:

```
dgd template check C:\Templates\my-letter.json
```

It says "The template is fine.", or lists each problem and where it is. Paste the list back to the AI model and ask it to fix them all. **From template** does the same check and shows the same list.

> Tip: Keep each template in its own folder, with its pictures next to it.

## What a template can't hold yet

Tables, charts and live values need data, so add them after the report is made, from **Tables & Calc**, **Charts** and the **Data Panel**. Headers and footers hold text, not pictures, and pictures are centred.
