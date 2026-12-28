# Check signed paper copies

Some reports are printed, signed by hand and scanned back. The **Smart Sign-Back Studio** puts the signatures from the scan onto the original PDF, and warns you if anything else on the paper changed, such as a number written over by hand.

It works only with PDFs exported with **Add sign-back corner marks** ticked (see [Export or print a report](export-pdf.md)). The four tiny corner squares let DocuGrid line the scan up with the PDF.

## 1. Load and line up

1. Open **Publish** and click the **Smart Sign-Back Studio** tab.
2. Click **Open PDF…** and pick the PDF exactly as DocuGrid exported it. If it was signed back before, see **More signatures later** below.
3. Click **Add scan or photo…** and pick the scan of a signed page. A phone photo works too.
4. DocuGrid finds which page it is, straightens it, and lists it with what it found. Leave **Page of the scan** on **Find the page for me** unless it picks the wrong page.
5. Add a scan for each signed page.

![The Sign-Back Studio with a signed page lined up and its ink shown](img/sign-back.jpg)

## 2. Look and clean up

- **Page with ink** shows the original page with the ink from the scan on top. **Straightened scan** shows the scan itself.
- Each scan is listed with **no warnings**, or with what DocuGrid noticed, such as a page that was **upside down** (it turns it round for you) or marks over the printed text.
- **A warning over the printed text can mean the paper was changed after printing.** Look at it closely before you go on.
- The **Clean-up brush** removes dust and specks from the ink. Pick a **Size**, then brush over the specks. **Undo stroke** takes the last one back. The warnings stay as they were found.

## Stop and go on later

DocuGrid keeps the review on your PC after every change: the scans, the ink and your brush strokes. You can close DocuGrid, or open another PDF, and nothing is lost.

- To go on, open the **Smart Sign-Back Studio** and click **Go on** beside the PDF under **Reviews kept on this PC**. Tick again that you have looked at the warnings before you save.
- If the PDF was moved or renamed since, click **Open PDF…** and pick it where it is now. The review comes back with it.
- **Delete**, clicked twice, removes a review. To remove the one that is open, take away its scans with **✕**.

> A kept review holds small pictures of the signed pages. They are in DocuGrid's own folder in your Windows account, not encrypted, and never in your report or its file. Delete a review when you no longer need it. DocuGrid keeps the last 20.

## 3. Save and seal

1. If there are warnings, tick **I have looked at the warnings on these pages**.
2. Click **Save signed PDF…** and pick a name.

The ink goes on its own locked layer in a copy of the PDF; the original pages stay exactly as they were. DocuGrid also writes a record (a SHA-256 fingerprint) into the copy.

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
