# Check signed paper copies

Some reports are printed, signed by hand and scanned back. The **Smart Sign-Back Studio** puts the signatures from the scan onto the original PDF, and warns you if anything else on the paper changed, such as a number written over by hand.

It works best with PDFs exported with **Add sign-back corner marks** ticked (see [Export or print a report](export-pdf.md)). The four tiny corner squares let DocuGrid line the scan up with the PDF exactly.

A PDF without them works too, also one that another program made, such as a letter saved from Word. DocuGrid then lines the scan up by what is printed on the page. That is a **weaker check**: compare the ink with the paper yourself before you save.

## 1. Load and line up

1. Open **Publish** and click the **Smart Sign-Back Studio** tab.
2. Click **Open PDF…** and pick the PDF that was printed, exactly as it was. If it was signed back before, see **More signatures later** below.
3. Click **Add scan or photo…** and pick the scan of a signed page. A phone photo works too.
4. DocuGrid finds which page it is, straightens it, and lists it with what it found. Leave **Page of the scan** on **Find the page for me** unless it picks the wrong page.
5. Add a scan for each signed page.

If a scan can't be lined up, DocuGrid says why, and may offer buttons under the message:

- **Page 3**, **Page 4** and so on: these pages look the same, such as an empty form that is in the PDF twice. Click the one that was signed.
- **Line up by its print**: the corner marks weren't found, for example because the scanner cut the corners off. This gives the weaker check.
- **Line it up by hand**: DocuGrid couldn't line the scan up by itself. See below.

### Line a scan up by hand

When a scan is refused, you can show DocuGrid a few places that are on both the page and the scan.

1. If the PDF has more than one page, pick the page under **Page of the scan** first.
2. Click **Line it up by hand**. The page and the scan appear side by side.
3. Click a sharp corner of the print on the page, such as the start of a line or the corner of a table. Then click the same place on the scan. A numbered dot marks each one.
4. Do this for 3 places, or 4 for a phone photo. Spread them over the page, near its corners, not in a row.
5. Click **Line up with these spots**.

A click on the page again moves the dot that waits for its place on the scan; a click on the scan again moves the last dot there. **Clear spots** starts over.

DocuGrid then lines the scan up from your spots and checks them against the print. If they don't agree, it says which spot is off, and you can pick it again. Nothing is taken on your spots alone, and it is still the weaker check.

![The Sign-Back Studio with a signed page lined up and its ink shown](img/sign-back.jpg)

## 2. Look and clean up

- **Page with ink** shows the original page with the ink from the scan on top. **Straightened scan** shows the scan itself.
- Each scan is listed with **no warnings**, or with what DocuGrid noticed, such as a page that was **upside down** (it turns it round for you) or marks over the printed text.
- **weaker check** beside a scan means that it was lined up by its print. Look at **Page with ink** and check that the signature sits where it is on the paper.
- **A warning over the printed text can mean the paper was changed after printing.** Look at it closely before you go on.
- The **Clean-up brush** removes dust and specks from the ink. Pick a **Size**, then brush over the specks. **Undo stroke** takes the last one back. The warnings stay as they were found.

## Stop and go on later

DocuGrid keeps the review on your PC after every change: the scans, the ink and your brush strokes. You can close DocuGrid, or open another PDF, and nothing is lost.

- To go on, open the **Smart Sign-Back Studio** and click **Go on** beside the PDF under **Reviews kept on this PC**. Tick again that you have looked at the warnings before you save.
- If the PDF was moved or renamed since, click **Open PDF…** and pick it where it is now. The review comes back with it.
- **Delete**, clicked twice, removes a review. To remove the one that is open, take away its scans with **✕**.

> A kept review holds small pictures of the signed pages. They are in DocuGrid's own folder in your Windows account, not encrypted, and never in your report or its file. Delete a review when you no longer need it. DocuGrid keeps the last 20.

## 3. Save and seal

1. Tick what the studio asks about, if it asks anything.
2. Click **Save signed PDF…** and pick a name.

The studio may ask for up to three ticks:

- **I have looked at the warnings on these pages**, when there are warnings.
- **I have compared the ink with the paper**, when a scan got the weaker check.
- **PDF readers may say that this PDF was changed after its digital signature**, when the PDF has one. Adding ink always changes the file, so sign on paper first and put the digital signature on last.

The ink goes on its own locked layer in a copy of the PDF; the original pages stay exactly as they were. DocuGrid also writes a record (a SHA-256 fingerprint) into the copy.

Before it saves, DocuGrid draws the signed pages and checks that the ink is where it was put and that nothing else changed. If not, it makes no signed PDF and says why.

## PDFs that can't be signed back

- **Encrypted PDFs**, with or without a password to open them.
- PDFs that are put together in a way that would move the ink, or that can't be read in full. This is rare.
- Pages with too little print to line a scan up with, when they have no corner marks. Lining up by hand doesn't help there either: the print has to agree with the spots.

For the first two, print or save the PDF as a new PDF in the program it came from, and open that one. The same scans fit it.

## More signatures later

A report that several people sign one after another goes through several rounds. Each round adds its ink to the PDF of the round before.

1. After you save the signed PDF, click **Start the next round**. On another day, click **Open PDF…** and pick the signed PDF.
2. The studio shows which round it is and which pages are signed already.
3. Add the scans of what was signed since, look at them and save as before. DocuGrid suggests a name such as `board-signed-2.pdf`.

- Only the new ink is taken from a scan. It doesn't matter whether people sign the same sheet of paper, a print of the signed PDF, or a copy that was printed before the others signed. For such an older copy, the studio says that the earlier signatures aren't on it.
- One page takes one scan in each round. If two people signed two copies of the same page, save after the first and add the second in the next round.
- Use the signed PDF exactly as DocuGrid saved it. If another program saved it again, or added a digital signature or comments, it can't take another round. Put a digital signature on last.
- Every round has its own locked layer, and a PDF can have up to 20.

## Check a signed PDF later

Click **Check a signed PDF…** and pick the file. DocuGrid says whether **the sign-back record checks out**, for every round, and lists what was signed in each.

> The record shows changes made by mistake, such as a file that was damaged or edited. It is not a digital signature: someone who wants to cheat could rebuild it. For legal signing, use your organisation's digital signature tools.
